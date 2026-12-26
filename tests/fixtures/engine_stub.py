#!/usr/bin/env python3
"""Stands in for the coding programs in the tests of outside engines.

It speaks Claude Code's stream of JSON lines when it is started as `claude`, and ACP
when it is started as `codex-acp`. What it does is up to the first word of a message:

  hi          answers, and says how many prompts the conversation had
  steps       runs a command, then answers
  slow        starts a command that ends only when it is stopped
  stuck       the same with a subagent in the background, and it ignores a stop
  ask         asks "Which colour?" and repeats the answer
  background  answers, and starts a turn of its own a moment later
  agent       the same with a subagent, whose report is announced
  orphan      starts a subagent, answers, and exits before the report
  watch       answers, and starts a turn of its own that ends only when it is stopped
  crash       writes a line to stderr and exits
  signin      nobody is signed in
  limit       the account ran out

Every start is noted in `starts` and every conversation in `<id>.talk`, both in its
working directory. A conversation without that file is lost.
"""

import json
import os
import sys
import threading
import time
import uuid

WRITE_LOCK = threading.Lock()


def send(message):
    with WRITE_LOCK:
        sys.stdout.write(json.dumps(message) + "\n")
        sys.stdout.flush()


def remember(conversation, prompt):
    with open(f"{conversation}.talk", "a") as talk:
        talk.write(json.dumps(prompt) + "\n")
    with open(f"{conversation}.talk") as talk:
        return len(talk.readlines())


def after(option):
    return sys.argv[sys.argv.index(option) + 1] if option in sys.argv else None


class Claude:
    MODELS = [
        {"value": "default", "resolvedModel": "stub-large", "supportedEffortLevels": ["low", "high"]},
        {"value": "small", "resolvedModel": "stub-small", "supportedEffortLevels": ["low"]},
        # Asked for an effort, the first notes it in `effort-asked` and never answers; the second exits.
        {"value": "mute", "resolvedModel": "stub-mute", "supportedEffortLevels": ["low", "high"]},
        {"value": "fragile", "resolvedModel": "stub-fragile", "supportedEffortLevels": ["low", "high"]},
    ]

    def __init__(self):
        self.id = after("--resume") or after("--session-id")
        self.model = after("--model") or "default"
        self.stopped = threading.Event()
        self.answered = threading.Event()
        self.answer = None

    def resolved(self):
        for model in self.MODELS:
            if self.model in (model["value"], model["resolvedModel"]):
                return model["resolvedModel"]
        return self.model

    def run(self):
        for line in sys.stdin:
            message = json.loads(line)
            if message["type"] == "control_request":
                self.control(message["request_id"], message["request"])
            elif message["type"] == "control_response":
                self.answer = message["response"]["response"]
                self.answered.set()
            else:
                self.stopped.clear()
                threading.Thread(target=self.turn, args=(message,), daemon=True).start()

    def control(self, request_id, request):
        response = {}
        if request["subtype"] == "initialize":
            response = {"models": self.MODELS}
        elif request["subtype"] == "set_model":
            self.model = request["model"]
            response = {"model": self.resolved()}
        elif request["subtype"] == "apply_flag_settings" and self.model == "mute":
            open("effort-asked", "w").close()
            return
        elif request["subtype"] == "apply_flag_settings" and self.model == "fragile":
            sys.stderr.write("out of luck\n")
            sys.stderr.flush()
            os._exit(1)
        elif request["subtype"] == "interrupt":
            self.stopped.set()
        send({
            "type": "control_response",
            "response": {"subtype": "success", "request_id": request_id, "response": response},
        })

    def init(self):
        send({"type": "system", "subtype": "init", "session_id": self.id, "model": self.resolved()})

    def say(self, text):
        name = uuid.uuid4().hex
        for event in (
            {"type": "message_start", "message": {"id": name}},
            {"type": "content_block_delta", "delta": {"type": "text_delta", "text": text}},
        ):
            send({"type": "stream_event", "session_id": self.id, "parent_tool_use_id": None, "event": event})

    def call(self, name, params):
        call = uuid.uuid4().hex
        content = [{"type": "tool_use", "id": call, "name": name, "input": params}]
        send({"type": "assistant", "parent_tool_use_id": None, "message": {"content": content}})
        return call

    def result_of(self, call, text, failed=False):
        content = [{"type": "tool_result", "tool_use_id": call, "content": text, "is_error": failed}]
        send({"type": "user", "parent_tool_use_id": None, "message": {"content": content}})

    def end(self, kind="human", **fields):
        send({
            "result": "",
            "is_error": False,
            "type": "result",
            "session_id": self.id,
            "origin": {"kind": kind},
            "usage": {"input_tokens": 10, "output_tokens": 5},
            **fields,
        })

    def turn(self, message):
        content = message["message"]["content"]
        text = content if isinstance(content, str) else content[0]["text"]
        word = text.split()[0]
        self.init()
        if word == "signin":
            return self.end(is_error=True, api_error="no_credential", result="Not logged in")
        if word == "limit":
            return self.end(is_error=True, api_error_status=429, result="You've hit your limit")
        if word == "crash":
            sys.stderr.write("out of luck\n")
            sys.stderr.flush()
            os._exit(1)
        count = remember(self.id, content)
        if word == "slow":
            return self.run_until_stopped("human")
        if word == "stuck":
            self.tasks([{"task_id": "b1", "task_type": "local_agent"}])
            self.say("Starting.")
            self.call("Bash", {"command": "sleep"})
            return None
        if word == "orphan":
            self.tasks([{"task_id": "b1", "task_type": "local_agent"}])
            self.say("Started it.")
            self.end()
            time.sleep(0.3)
            os._exit(1)
        if word == "watch":
            self.say("Watching.")
            self.end()
            time.sleep(0.3)
            self.stopped.clear()
            self.init()
            return self.run_until_stopped("task-notification")
        if word == "steps":
            self.say("I will run it.")
            self.result_of(self.call("Bash", {"command": "ls"}), "notes.txt")
            self.say("It ran.")
            return self.end()
        if word == "ask":
            questions = [{"question": "Which colour?", "options": [{"label": "Red"}, {"label": "Blue"}]}]
            self.answered.clear()
            send({
                "type": "control_request",
                "request_id": "q1",
                "request": {
                    "subtype": "can_use_tool",
                    "tool_name": "AskUserQuestion",
                    "tool_use_id": "t1",
                    "input": {"questions": questions},
                },
            })
            self.answered.wait()
            chosen = self.answer.get("updatedInput", {}).get("answers", {})
            self.say(f"You said {chosen.get('Which colour?', 'nothing')}.")
            return self.end()
        if word in ("background", "agent"):
            kind = "local_agent" if word == "agent" else "local_bash"
            self.tasks([{"task_id": "b1", "task_type": kind}])
            self.say("Started it.")
            self.end()
            time.sleep(0.3)
            send({"type": "system", "subtype": "task_notification", "summary": "The work ended"})
            self.tasks([])
            self.init()
            self.say("It is done.")
            return self.end("task-notification")
        self.say(f"Hello, prompt {count}.")
        return self.end()

    def run_until_stopped(self, kind):
        self.say("Starting.")
        call = self.call("Bash", {"command": "sleep"})
        self.stopped.wait()
        self.result_of(call, "stopped", True)
        return self.end(kind, is_error=True, terminal_reason="aborted_tools")

    def tasks(self, tasks):
        send({"type": "system", "subtype": "background_tasks_changed", "tasks": tasks})


class Acp:
    def __init__(self):
        self.id = None
        self.model = "stub-large"
        self.prompt = None
        self.stopped = threading.Event()
        self.answered = threading.Event()
        self.answer = None

    def options(self):
        choices = [{"value": value, "name": value} for value in ("stub-large", "stub-small")]
        return [{"id": "model", "name": "Model", "type": "select", "currentValue": self.model, "options": choices}]

    def run(self):
        for line in sys.stdin:
            message = json.loads(line)
            method, params = message.get("method"), message.get("params", {})
            if method is None:
                self.answer = message.get("result")
                self.answered.set()
            elif method == "session/cancel":
                self.stopped.set()
            elif method == "session/prompt":
                self.stopped.clear()
                threading.Thread(target=self.turn, args=(message["id"], params["prompt"]), daemon=True).start()
            else:
                self.request(message["id"], method, params)

    def reply(self, request_id, result):
        send({"jsonrpc": "2.0", "id": request_id, "result": result})

    def fail(self, request_id, code, words):
        send({"jsonrpc": "2.0", "id": request_id, "error": {"code": code, "message": words}})

    def request(self, request_id, method, params):
        if method == "initialize":
            self.reply(request_id, {"protocolVersion": 1, "agentCapabilities": {}})
        elif method == "session/new":
            self.id = uuid.uuid4().hex
            with open(f"{self.id}.opened", "w") as opened:
                json.dump(params, opened)
            self.reply(request_id, {"sessionId": self.id, "configOptions": self.options()})
        elif method == "session/resume":
            self.id = params["sessionId"]
            if os.path.exists(f"{self.id}.talk"):
                self.reply(request_id, {"configOptions": self.options()})
            else:
                self.fail(request_id, -32002, f"Session not found: {self.id}")
        elif method == "session/set_config_option":
            self.model = params["value"]
            self.reply(request_id, {"configOptions": self.options()})
        elif method == "session/set_mode":
            self.reply(request_id, {})
        else:
            self.fail(request_id, -32601, f"Method not found: {method}")

    def update(self, update, **fields):
        update = {"sessionUpdate": update, **fields}
        send({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": self.id, "update": update}})

    def say(self, text):
        self.update("agent_message_chunk", messageId=uuid.uuid4().hex, content={"type": "text", "text": text})

    def turn(self, request_id, prompt):
        word = prompt[0]["text"].split()[0]
        if word == "signin":
            return self.fail(request_id, -32000, "Authentication required")
        if word == "limit":
            return self.fail(request_id, -32003, "Quota exceeded.")
        count = remember(self.id, prompt)
        reason = "end_turn"
        if word in ("slow", "steps"):
            self.update("tool_call", toolCallId="c1", kind="execute", title="ls", status="in_progress")
            if word == "slow":
                self.stopped.wait()
                reason = "cancelled"
            self.update(
                "tool_call_update",
                toolCallId="c1",
                status="failed" if word == "slow" else "completed",
                _meta={"terminal_output_delta": {"data": "notes.txt"}},
            )
        elif word == "ask":
            self.answered.clear()
            field = {"type": "string", "title": "Which colour?", "oneOf": [{"const": "Blue", "title": "Blue"}]}
            send({
                "jsonrpc": "2.0",
                "id": "q1",
                "method": "elicitation/create",
                "params": {
                    "sessionId": self.id,
                    "mode": "form",
                    "message": "Which colour?",
                    "requestedSchema": {"type": "object", "properties": {"question_0": field}},
                },
            })
            self.answered.wait()
            self.say(f"You said {self.answer.get('content', {}).get('question_0', 'nothing')}.")
        else:
            self.say(f"Hello, prompt {count}.")
        usage = {"inputTokens": 10, "outputTokens": 5, "thoughtTokens": 2}
        return self.reply(request_id, {"stopReason": reason, "usage": usage})


def main():
    with open("starts", "a") as starts:
        starts.write(json.dumps({"pid": os.getpid(), "args": sys.argv[1:], "secret": os.environ.get("OCTOHUB_API_KEY")}) + "\n")
    if os.path.basename(sys.argv[0]) != "claude":
        return Acp().run()
    program = Claude()
    if after("--resume") and not os.path.exists(f"{program.id}.talk"):
        program_lost = {"type": "result", "is_error": True, "startup_failure_reason": "resume_target_not_found"}
        sys.stdin.readline()
        send(program_lost)
        return None
    return program.run()


if __name__ == "__main__":
    main()
