package net.decatron.look;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.components.AbstractButton;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.network.chat.Component;

/**
 * Un botón del diseño. El dibujo lo hace {@link Stage}; esto pone el teclado, el narrador y el ratón del juego.
 * Si reemplaza a un botón de Minecraft, al pulsarlo se pulsa ese: hace exactamente lo mismo.
 */
final class DesignButton extends AbstractButton {
    /** Posición en la página: {@code order} de la parte y, en las redes, cuál enlace. */
    final int order, item;
    private final AbstractButton original;
    private final Runnable run;
    /** Brillo al señalarlo, de 0 a 1. */
    float glow;

    DesignButton(int order, int item, Component label, AbstractButton original, Runnable run) {
        super(0, 0, 1, 1, label);
        this.order = order; this.item = item; this.original = original; this.run = run;
    }

    void follow() {
        if (original == null) return;
        active = original.active; visible = original.visible;
        if (getTooltip() != original.getTooltip()) setTooltip(original.getTooltip());
    }

    boolean isVisible() { return visible; }
    void place(int width, int height, int x, int y) { this.width = width; this.height = height; setX(x); setY(y); }
    boolean lit() { return isHovered() || isFocused() && Minecraft.getInstance().getLastInputType().isKeyboard(); }

    @Override public void onPress() { if (original != null) original.onPress(); else run.run(); }
    @Override protected void renderWidget(GuiGraphics g, int mouseX, int mouseY, float partial) {}
    @Override protected void updateWidgetNarration(NarrationElementOutput out) { defaultButtonNarrationText(out); }
}
