#image("assets/shape.svg", alt: "A teal rectangle")

#image("assets/pixel.png")

Inline #box(image("assets/pixel.png", alt: "dot")) in text.

#image(bytes(read("assets/shape.svg")), alt: "Generated")

#image("assets/shape.pdf", alt: "A PDF page")

#image(bytes((0, 128, 128)), format: (encoding: "rgb8", width: 1, height: 1), alt: "Raw pixels")
