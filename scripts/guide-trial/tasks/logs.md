Make an analyzer for my own log files using bensyverson/wb.

I have plain-text log files: each line is a timestamp, then a level word, then a message, and I want to choose a file or drop it on the page, see how many lines there are of each level, and see the lines that match what I type. I type either words, which should match whatever their capitals, or a pattern such as `user=\d+` or `timed? out|refused`. If the file is empty or a line does not have that shape, tell me plainly.
