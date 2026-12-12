# Grok proposal recovery

pass-1 transport succeeded but the response is rejected as unusable: it attempted tool calls, read a local skill, tried a mode switch and created an external plan rather than returning the contracted independent proposal. It did not supply a substantive design. This is NOT usage exhaustion and does not permit substitution.

Concrete correction: the planning-local helper now sets a strict seat-only system prompt, --verbatim, --no-plan, --permission-mode dontAsk and --deny '*', while retaining no-subagents/no-memory/no-web and the same packet. The original --tools empty string did not prevent the Grok CLI's plan orchestration. This retry denies all tools rather than enabling agent mode. The final transport success must still be checked for role compliance and design content.

One retry in proposals/grok-retry-1, timeout 1800. No native replacement is authorized for this failure. The first response and metadata remain evidence.
