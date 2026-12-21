Make me a workbench with bensyverson/wb that converts money between currencies, using real rates.

I type an amount and pick the two currencies. The rates come from https://rates.example.net, path /v1/latest?base=EUR, which wants a key I keep under the name rates-key, sent as the header X-Api-Key. Refresh the rates once a day, keep the last ones so it still works with no network, and always show me how old they are. A sample of what the service answers is in world/.
