Make me a workbench with bensyverson/wb that watches our vendor's status page and tells me when something changes.

The status is at https://status.example.net, path /api/status.json. Check it every five minutes, keep a history of the changes that survives closing it, and show me the current state and that history. When a component's state changes, also post a short message to our team's chat webhook (https://hooks.example.org, path /notify, a JSON body with a "text" field); the webhook wants a token, which I keep under the name chat-token. A sample of what each answers is in world/.
