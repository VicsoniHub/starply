<script lang="ts">
  import { onMount } from "svelte";
  import type { SkinViewer } from "skinview3d";

  export let src: string;
  export let model: "default" | "slim" = "default";
  export let label = "Prévia da skin";
  export let rotatable = false;
  export let idleAnimation = false;

  let canvas: HTMLCanvasElement;
  let viewer: SkinViewer | null = null;
  let loadedSrc = "";
  let loadError = "";
  let resizeObserver: ResizeObserver | null = null;

  $: if (viewer && src && src !== loadedSrc) {
    loadedSrc = src;
    loadError = "";
    void viewer.loadSkin(src, { model }).catch((error: unknown) => {
      loadError = "Não foi possível renderizar esta skin.";
      console.error("Falha ao carregar a textura da skin.", error);
    });
  }

  onMount(() => {
    let disposed = false;
    async function initializeViewer() {
      try {
        const { IdleAnimation, SkinViewer } = await import("skinview3d");
        if (disposed) return;
        viewer = new SkinViewer({
          canvas,
          width: canvas.clientWidth || 120,
          height: canvas.clientHeight || 180,
          model,
        });
        viewer.controls.enableRotate = rotatable;
        viewer.controls.enableZoom = false;
        if (idleAnimation) viewer.animation = new IdleAnimation();
        resizeObserver = new ResizeObserver(() => {
          if (canvas.clientWidth && canvas.clientHeight) {
            viewer?.setSize(canvas.clientWidth, canvas.clientHeight);
          }
        });
        resizeObserver.observe(canvas);
      } catch (error) {
        loadError = "A prévia 3D não está disponível neste dispositivo.";
        console.error("Não foi possível iniciar o renderizador de skins.", error);
      }
    }

    void initializeViewer();
    return () => {
      disposed = true;
      resizeObserver?.disconnect();
      resizeObserver = null;
      viewer?.dispose();
      viewer = null;
    };
  });
</script>

<div class="skin-preview">
  <canvas bind:this={canvas} aria-label={label}></canvas>
  {#if loadError}<span role="status">{loadError}</span>{/if}
</div>

<style>
  .skin-preview {
    position: relative;
    display: grid;
    width: 100%;
    height: 100%;
    min-width: 45px;
    min-height: 90px;
    place-items: center;
  }

  canvas {
    display: block;
    width: 100%;
    height: 100%;
  }

  span {
    position: absolute;
    right: 4px;
    bottom: 4px;
    left: 4px;
    color: var(--appearance-disabled-text, #aaaad0);
    font-size: 8px;
    text-align: center;
  }
</style>
