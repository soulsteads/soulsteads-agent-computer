"""Disposable X11 fixture: first click changes color, second closes."""
import tkinter as tk

root = tk.Tk()
root.overrideredirect(True)
root.geometry("360x160+80+80")
root.configure(background="#b94b34")
confirmed = False


def clicked(_):
    global confirmed
    if confirmed:
        root.destroy()
    else:
        confirmed = True
        root.configure(background="#21865a")


root.bind("<Button-1>", clicked)
root.mainloop()
