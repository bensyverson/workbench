# What a workbench cannot do

A workbench is one person's page. For a request that needs something below, offer the workbench *about* it: the rules, the model, the simulation, the log.

    First:  check the request against "Out"
    Learn:  `guide/topics/host.md` for what the page can take and keep
    Help:   `wb help <topic>`

## Out

    other people    no server, sync, chat or shared data
    accounts        no sign-in, passwords or payments; a key for a service it calls is fine (outside.md)
    alone           nothing runs while the page is closed
    media           no microphone, camera or video; pictures are PNG and JPEG (host.md)
    devices         no serial, USB or Bluetooth; MIDI comes in and does not go out
    GPU             no meshes or compute, and no pass that reads the last frame's picture (gpu.md: a mean over passes)
    your JavaScript none: a package is Bench

## In, though you might guess otherwise

    a person's own file, today's date, values kept between visits, saving a file   host.md
    calling a web service, a model or a connector                                  outside.md
    files the package ships, text or `Bytes`                                       data-files.md
    a grid of pixels computed each step: `image(<w>, <h>, <rgba>)`                 reference/VIEWS.md `[image.node]`

## How much fits in a frame

One call has 10,000,000 counted steps. The page runs `init` and `step` compiled and runs views on an interpreter many times slower, so a loop over pixels or cells goes in `step`, which stores the `Bytes`; the view only passes them to `image`. On a fast laptop one compiled pass over a 256 by 256 grid takes from 1 to 12 ms, by what each cell does, and a 60 per second clock leaves 16 ms for all of it.
