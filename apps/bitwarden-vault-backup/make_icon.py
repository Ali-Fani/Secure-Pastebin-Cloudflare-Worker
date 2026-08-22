from PIL import Image, ImageDraw

size = 256
image = Image.new("RGBA", (size, size), (10, 15, 28, 255))
draw = ImageDraw.Draw(image)
# layered indigo rounded tile
draw.rounded_rectangle((18, 18, 238, 238), radius=54, fill=(38, 55, 98, 255), outline=(129, 164, 255, 180), width=4)
# shield polygon
draw.polygon([(128, 47), (191, 71), (187, 132), (165, 180), (128, 207), (91, 180), (69, 132), (65, 71)], fill=(113, 150, 239, 255), outline=(226, 235, 255, 255))
# lock body
draw.rounded_rectangle((96, 117, 160, 169), radius=10, fill=(18, 28, 54, 255))
draw.arc((108, 88, 148, 135), 180, 360, fill=(18, 28, 54, 255), width=12)
draw.ellipse((124, 137, 132, 145), fill=(164, 197, 255, 255))
draw.line((128, 145, 128, 157), fill=(164, 197, 255, 255), width=4)
image.save("src-tauri/icons/icon.png")
image.save("src-tauri/icons/icon.ico", sizes=[(256, 256), (128, 128), (64, 64), (32, 32), (16, 16)])
