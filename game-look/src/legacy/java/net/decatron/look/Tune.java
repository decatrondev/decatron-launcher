package net.decatron.look;

import net.minecraft.client.resources.sounds.AbstractTickableSoundInstance;
import net.minecraft.client.resources.sounds.SoundInstance;
import net.minecraft.client.sounds.SoundManager;
import net.minecraft.client.sounds.WeighedSoundEvents;
import net.minecraft.sounds.SoundEvent;
import net.minecraft.sounds.SoundSource;

/** La canción, como una música más del juego. El volumen lo lleva {@link Music}. */
final class Tune extends AbstractTickableSoundInstance {
    private final float loud;

    Tune(float loud) {
        super(SoundEvent.createVariableRangeEvent(Old.MUSIC), SoundSource.MUSIC, SoundInstance.createUnseededRandom());
        this.loud = loud;
        looping = true; relative = true; attenuation = Attenuation.NONE;
    }

    @Override public WeighedSoundEvents resolve(SoundManager m) { sound = Old.sound(); return new WeighedSoundEvents(Old.MUSIC, null); }
    @Override public float getVolume() { return loud * Music.gain(); }
    @Override public float getPitch() { return 1; }
    @Override public boolean canStartSilent() { return true; }
    @Override public void tick() {}
}
