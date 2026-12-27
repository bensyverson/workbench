Make me a currency converter with real rates using bensyverson/wb.

I type an amount and pick the two currencies. The rates are at https://rates.example.net, path /v1/latest, with base=EUR in the query, and it wants a key I keep under the name rates-key, sent as the header X-Api-Key. Get new rates once a day, keep the last ones so that it still works with no network, and always show me how old they are. What the service answers is in latest.json. I want its text to say `<amount> <from> = <result to two decimals> <to>` and then `rates: <whole hours> h old`, or `rates: none` before it has any.
