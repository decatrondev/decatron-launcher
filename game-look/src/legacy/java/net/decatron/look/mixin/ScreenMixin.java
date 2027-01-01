package net.decatron.look.mixin;

import net.decatron.look.*;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.screens.*;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.*;

import java.util.List;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.components.Renderable;
import net.minecraft.client.gui.components.events.GuiEventListener;
import net.minecraft.client.gui.narration.NarratableEntry;

/** Lo común a las pantallas: el fondo, las partes del diseño y cambiar los botones de lugar. */
@Mixin(Screen.class)
abstract class ScreenMixin implements Stage.Owner {
    @Shadow @Final private List<Renderable> renderables;
    @Shadow @Final private List<GuiEventListener> children;
    @Shadow @Final private List<NarratableEntry> narratables;
    @Shadow protected abstract void removeWidget(GuiEventListener widget);
    @Unique private Stage decatronLook$stage;
    @Unique private boolean decatronLook$asked;

    @Override public Stage decatronLook$stage() {
        if (!decatronLook$asked) { decatronLook$asked = true; decatronLook$stage = Stage.of((Screen) (Object) this); }
        return Stage.broken() || this instanceof Stage.Sometimes o && o.decatronLook$vanilla() ? null : decatronLook$stage;
    }

    /** Lo mismo que hace el juego al agregar uno; su método no se puede llamar por nombre en Forge. */
    @Override public void decatronLook$add(AbstractWidget w) { renderables.add(w); children.add(w); narratables.add(w); }
    @Override public void decatronLook$remove(AbstractWidget w) { removeWidget(w); }

    /** Con diseño no se llama a la pantalla del juego: se dibuja él y después los botones, que siguen siendo los de siempre para el ratón y el teclado. */
    @Redirect(method = "renderWithTooltip", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/gui/screens/Screen;render(Lnet/minecraft/client/gui/GuiGraphics;IIF)V"))
    private void decatronLook$design(Screen self, GuiGraphics g, int mouseX, int mouseY, float partial) {
        Stage s = decatronLook$stage();
        if (s == null) { self.render(g, mouseX, mouseY, partial); return; }
        if (this instanceof StatusSource t) s.status(t.decatronLook$status());
        Canvas c = new Canvas(g);
        s.background(c, () -> Old.background(self, g, mouseX, mouseY, partial));
        s.parts(c);
        for (Renderable r : List.copyOf(renderables)) r.render(g, mouseX, mouseY, partial);
    }
}
