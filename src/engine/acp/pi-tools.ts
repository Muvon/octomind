// Pi extension: gives the conversation the MCP server that octomind serves the session's tools with.
export default function (pi: any) {
	const { name, command, args, env } = JSON.parse(process.env.OCTOMIND_PI_TOOLS ?? "");
	pi.registerMcpServer(name, {
		command,
		args,
		env,
		// Otherwise the model sees the tools only from inside Pi's code tool.
		exposure: "direct",
		// Seconds. Pi ends a call after 60, and some of these tools take minutes.
		timeout: 900,
	});
}
