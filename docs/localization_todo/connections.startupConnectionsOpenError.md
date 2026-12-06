# connections.startupConnectionsOpenError

- **English value**: `Could not open startup Connections: {{message}}`
- **Namespace**: `connections`
- **File/component**: `src/app/startupConnections.ts`
- **UI role**: `error`
- **User flow**: Status Bar error when KKTerm cannot load or open the Connections set to open at app start.
- **Tone**: Neutral error sentence.
- **Placeholders**: {{message}} — the underlying error text; must survive unchanged
- **Context/meaning**: "Startup Connections" = the saved Connections that open automatically when KKTerm launches.
- **Domain notes**: Connection is the durable saved resource. Best-effort translations require an intentional review.
