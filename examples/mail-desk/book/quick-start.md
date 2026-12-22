# Quick Start

Mail desk searches your mail and sends one message, through your own Gmail connector. It works where this page is a Claude artifact.

1. Type a search as you would in Gmail. [Or take this one, mail of the last week](wb:control?name=find&value=newer_than%3A7d).
2. Press *Search*. Claude may ask whether the page may use Gmail.
3. [Go back to the desk](wb:show?pane=desk), fill in *To*, *Subject* and *Message*, and press *Send*. You are shown the exact request first, and nothing is sent until you say yes. Claude may ask once more.
4. [See the tool that sends](wb:reveal?file=mail-desk.bench&name=mailer): the page may call this one and the search, and no other.

On a plain page there is no Gmail: the page says so before it starts and offers *Run anyway*, and each press then says that Gmail cannot be reached.
