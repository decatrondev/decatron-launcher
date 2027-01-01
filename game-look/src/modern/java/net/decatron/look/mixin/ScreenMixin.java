package net.decatron.look.mixin;

import net.decatron.look.*;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.*;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.*;

import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.components.Renderable;
import net.minecraft.client.gui.components.events.GuiEventListener;
import net.minecraft.client.gui.narration.NarratableEntry;

/** Lo común a las pantallas: el fondo, las partes del diseño y cambiar los botones de lugar. */
@Mixin(Screen.class)
abstract class ScreenMixin implements Stage.Owner {
    @Shadow public int width;
    @Shadow public int height;
    @Shadow protected abstract <T extends GuiEventListener & Renderable & NarratableEntry> T addRenderableWidget(T widget);
    @Shadow protected abstract void removeWidget(GuiEventListener widget);
    @Unique private Stage decatronLook$stage;
    @Unique private boolean decatronLook$asked;

    @Override public Stage decatronLook$stage() {
        if (!decatronLook$asked) { decatronLook$asked = true; decatronLook$stage = Stage.of((Screen) (Object) this); }
        return Stage.broken() || this instanceof Stage.Sometimes o && o.decatronLook$vanilla() ? null : decatronLook$stage;
    }

    @Override public void decatronLook$add(AbstractWidget w) { addRenderableWidget(w); }
    @Override public void decatronLook$remove(AbstractWidget w) { removeWidget(w); }

    @Redirect(method = "extractRenderStateWithTooltipAndSubtitles", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/gui/screens/Screen;extractBackground(Lnet/minecraft/client/gui/GuiGraphicsExtractor;)V"))
    private void decatronLook$design(Screen self, GuiGraphicsExtractor g) {
        Stage s = decatronLook$stage();
        if (s == null) { self.extractBackground(g); return; }
        s.background(new Canvas(g), () -> self.extractBackground(g));
    }

    @Inject(method = "extractRenderState", at = @At("HEAD"))
    private void decatronLook$parts(GuiGraphicsExtractor g, CallbackInfo ci) {
        Stage s = decatronLook$stage();
        if (s != null) s.parts(new Canvas(g));
    }

    /** El paisaje que va detrás de casi todas las pantallas fuera de la partida. */
    @Inject(method = "extractPanorama", at = @At("HEAD"), cancellable = true)
    private void decatronLook$background(GuiGraphicsExtractor g, CallbackInfo ci) {
        if (decatronLook$stage() != null || Stage.behind(new Canvas(g)) || Draw.background(new Canvas(g), width, height, (Object) this instanceof TitleScreen)) ci.cancel();
    }
}
