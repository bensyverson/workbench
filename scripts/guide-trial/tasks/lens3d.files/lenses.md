# The three lenses I want to start with

Every size is in millimeters. Light goes in at the front and out at the back. A surface "bulges out toward the front" when its center of curvature is behind it, and "bulges out toward the back" when the center is ahead of it. Each lens is a list of surfaces from the front to the back, each followed by what is behind it (a glass from glasses.csv, or air), the distance to the next surface along the axis, and the clear radius of the surface. The glass data are in glasses.csv.

## thick singlet

N-BK7. 25 across, 5 thick at the center. Front surface: bulges out toward the front, radius 50. Back surface: bulges out toward the back, radius 50. The front surface is the stop.

## cemented doublet

25 across. Two glasses glued together, the front one N-BK7, the back one F2.

1. Front: bulges out toward the front, radius 44.78. Behind it: 6 of N-BK7. Clear radius 12.5.
2. Glued face: bulges out toward the back, radius 44.78. Behind it: 3 of F2. Clear radius 12.5.
3. Back: bulges out toward the back, radius 812. Behind it: air. Clear radius 12.5.

The front surface is the stop.

## Sonnar

Bertele's Sonnar (US patent 1,998,704, Example I; focal length 100, f/2). The patent's glasses are not in the catalog, so each is replaced by the nearest catalog glass, named here with the patent's six-digit code: 619605 by N-SK16, 671473 by N-BAF10, 689312 by N-SF8, 565558 by N-SK11, 465657 by N-FK5.

| # | Surface | Radius | Behind it | Thickness | Clear radius |
|---|---|---|---|---|---|
| 1 | bulges out toward the front | 57.0 | N-SK16 (619605) | 8.0 | 34.5 |
| 2 | bulges out toward the front | 146.3 | air | 0.4 | 31.5 |
| 3 | bulges out toward the front | 36.2 | N-BAF10 (671473) | 10.0 | 31.5 |
| 4 | bulges out toward the front | 110.0 | N-FK5 (465657) | 6.0 | 25.5 |
| 5 | bulges out toward the back | 300.0 | N-SF8 (689312) | 6.8 | 21.5 |
| 6 | bulges out toward the front | 23.7 | air | 7.5 | 18.0 |
| 7 | flat; this is the stop | none | air | 7.5 | 15.0 |
| 8 | bulges out toward the front | 200.0 | N-SK11 (565558) | 2.0 | 16.0 |
| 9 | bulges out toward the front | 30.7 | N-BAF10 (671473) | 12.0 | 16.5 |
| 10 | bulges out toward the back | 152.64 | air | (the last) | 17.0 |

## How I want the numbers written

One line for each lens and wavelength, then one for the spot, each starting with the lens's name as above (thick singlet, cemented doublet, Sonnar):

    <lens> <wavelength> nm: focal <number> mm, back <number> mm
    <lens> spot: <number> um

The focal length and back focal distance are the paraxial ones at the wavelength in the line, and the back focal distance is measured from the last surface. The spot is for the thick singlet only, at f/4 (the entrance beam as wide as the focal length divided by 4), in the plane of its 587.6 nm paraxial focus.
