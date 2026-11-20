<script lang="ts">
  type Page = "home" | "instances" | "locker";

  let activePage: Page = "home";

  const navItems: { id: Page; label: string; icon: string }[] = [
    { id: "home", label: "Início", icon: "home" },
    { id: "instances", label: "Instâncias", icon: "compass" },
    { id: "locker", label: "Locker", icon: "shirt" },
  ];

  const servers = [
    { name: "Hypixel", address: "hypixel.net", theme: "hypixel" },
    { name: "Hypixel", address: "hypixel.net", theme: "hypixel" },
    { name: "Mush", address: "mushmc.com.br", theme: "mush" },
    { name: "Mush", address: "mushmc.com.br", theme: "mush" },
  ];

  const instances = [
    { name: "For PvP", version: "Fabric 1.21.11", style: "blue" },
    { name: "Legacy", version: "Forge 1.8.9", style: "purple" },
  ];

  const outfits = [
    { name: "Thxago", style: "gold" },
    { name: "Vicsoni", style: "brown", selected: true },
  ];
</script>

<svelte:head>
  <title>Starply — Launcher</title>
  <meta
    name="description"
    content="Prévia visual da interface do launcher Starply."
  />
</svelte:head>

<div class="app-shell">
  <header class="topbar">
    <a class="brand" href="#home" aria-label="Starply, início" onclick={() => (activePage = "home")}>
      <span class="brand-mark">S</span>
      <span>STARPLY</span>
    </a>
    <div class="online-status"><span></span> 128 online</div>
    <div class="topbar-spacer"></div>
    <div class="top-chip"><span class="coin">●</span> 94</div>
    <div class="top-chip pro"><span>★</span> PRO</div>
    <div class="profile-chip"><span class="profile-face">V</span> Vicsoni <span class="chevron">⌄</span></div>
    <div class="window-dots" aria-hidden="true"><span>−</span><span>□</span><span>×</span></div>
  </header>

  <div class="workspace">
    <aside class="sidebar" aria-label="Navegação principal">
      <nav class="nav-list">
        {#each navItems as item}
          <button
            class:active={activePage === item.id}
            class="nav-button"
            type="button"
            aria-label={item.label}
            aria-current={activePage === item.id ? "page" : undefined}
            onclick={() => (activePage = item.id)}
          >
            {#if item.icon === "home"}
              <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m3 10 9-7 9 7v10a1 1 0 0 1-1 1h-5v-7H9v7H4a1 1 0 0 1-1-1z" /></svg>
            {:else if item.icon === "compass"}
              <svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="9" /><path d="m15.8 8.2-2.2 5.4-5.4 2.2 2.2-5.4z" /></svg>
            {:else}
              <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m4 5 5-2 3 3 3-3 5 2 2 5-4 2v9H6v-9l-4-2z" /></svg>
            {/if}
          </button>
        {/each}
      </nav>
      <button class="nav-button settings-button" type="button" aria-label="Configurações">
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 8.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7Zm8 4.8v-2.6l-2-.7a6.5 6.5 0 0 0-.6-1.4l.9-1.9-1.8-1.8-1.9.9a6.5 6.5 0 0 0-1.4-.6l-.7-2h-2.6l-.7 2a6.5 6.5 0 0 0-1.4.6l-1.9-.9-1.8 1.8.9 1.9a6.5 6.5 0 0 0-.6 1.4l-2 .7v2.6l2 .7a6.5 6.5 0 0 0 .6 1.4l-.9 1.9 1.8 1.8 1.9-.9a6.5 6.5 0 0 0 1.4.6l.7 2h2.6l.7-2a6.5 6.5 0 0 0 1.4-.6l1.9.9 1.8-1.8-.9-1.9a6.5 6.5 0 0 0 .6-1.4z" /></svg>
      </button>
    </aside>

    <main class="main-content">
      {#if activePage === "home"}
        <div class="home-layout">
          <section class="home-primary">
            <div class="hero-panel">
              <div class="hero-glow"></div>
              <div class="hero-copy">
                <p class="eyebrow">SEU MUNDO, DO SEU JEITO</p>
                <h1>Olá, Vicsoni</h1>
                <p class="hero-subtitle">Sua próxima aventura começa aqui.</p>
                <div class="hero-actions">
                  <button class="button button-green" type="button"><span class="play-triangle"></span> Jogar agora</button>
                  <button class="button button-soft" type="button" aria-label="Configurações da versão">⚙</button>
                </div>
                <p class="version-note">Minecraft Java · 1.21.11 · Fabric</p>
              </div>
              <div class="pixel-character hero-character" aria-hidden="true"><span></span></div>
              <div class="hero-orbit orbit-one"></div>
              <div class="hero-orbit orbit-two"></div>
            </div>

            <section class="servers-section">
              <div class="section-heading">
                <div><p class="eyebrow">VOLTAR A JOGAR</p><h2>Servidores recentes <span>›</span></h2></div>
                <button class="text-button" type="button">Ver todos <span>›</span></button>
              </div>
              <div class="server-grid">
                {#each servers as server}
                  <article class="server-card" class:server-hypixel={server.theme === "hypixel"} class:server-mush={server.theme === "mush"}>
                    <div class="server-emblem">{server.theme === "mush" ? "M" : "H"}</div>
                    <div class="server-copy"><h3>{server.name}</h3><span>{server.address}</span></div>
                    <button class="round-play" type="button" aria-label={"Jogar em " + server.name}><span class="play-triangle"></span></button>
                  </article>
                {/each}
              </div>
            </section>
          </section>

          <aside class="home-aside">
            <section class="news-panel">
              <div class="section-heading compact"><h2>Novidades <span>›</span></h2></div>
              <article class="news-card news-one"><span class="news-tag">STARPLY</span><h3>Um novo mundo<br />te espera</h3></article>
              <article class="news-card news-two"><span class="news-tag">COMUNIDADE</span><h3>Jogue com<br />seus amigos</h3></article>
            </section>
            <section class="recent-panel">
              <div class="section-heading compact"><h2>Últimas instâncias <span>›</span></h2></div>
              <div class="recent-instance">
                <div class="instance-swatch"></div><div><h3>For PvP</h3><span>Fabric 1.21.11</span></div>
                <button class="round-play small" type="button" aria-label="Iniciar For PvP"><span class="play-triangle"></span></button>
              </div>
            </section>
          </aside>
        </div>
      {:else if activePage === "instances"}
        <div class="page-layout">
          <section class="instances-page">
            <div class="page-heading"><div><p class="eyebrow">SUA BIBLIOTECA</p><h1>Instâncias</h1></div><span class="count-pill">02 INSTÂNCIAS</span></div>
            <div class="instance-toolbar">
              <div class="search-box"><span>⌕</span><span>Buscar instâncias...</span></div>
              <button class="icon-button" type="button" aria-label="Etiquetas">◇</button>
              <button class="icon-button" type="button" aria-label="Filtros">≡</button>
              <button class="button button-dark" type="button">＋ Criar grupo</button>
              <button class="button button-purple" type="button">＋ Nova instância</button>
            </div>
            <div class="instance-grid">
              {#each instances as instance}
                <article class="instance-card" class:instance-blue={instance.style === "blue"} class:instance-purple={instance.style === "purple"}>
                  <div class="instance-art"><span class="instance-monogram">{instance.name === "For PvP" ? "P" : "L"}</span><span class="instance-version">{instance.version}</span></div>
                  <div class="instance-card-footer"><div><h2>{instance.name}</h2><p>{instance.version}</p></div><button class="round-play" type="button" aria-label={"Iniciar " + instance.name}><span class="play-triangle"></span></button></div>
                </article>
              {/each}
            </div>
            <div class="empty-space-note">Suas próximas aventuras cabem aqui.</div>
          </section>
          <aside class="details-panel">
            <p class="eyebrow">INSTÂNCIA SELECIONADA</p>
            <h2>For PvP</h2>
            <div class="avatar-stage"><div class="pixel-character detail-character"><span></span></div><span class="avatar-shadow"></span></div>
            <dl class="stats-list"><div><dt>Versão</dt><dd>1.21.11</dd></div><div><dt>Mods</dt><dd>128</dd></div><div><dt>Última vez</dt><dd>há 2 semanas</dd></div></dl>
            <div class="mode-switch"><span>Um jogador</span><span class="mode-active">Multijogador</span></div>
            <div class="server-preview"><div class="server-emblem">M</div><div><strong>KaizenMC</strong><span>kaizenmc.gg</span></div><button class="button button-blue" type="button">Entrar</button></div>
            <button class="button button-green start-button" type="button"><span class="play-triangle"></span> Iniciar instância</button>
          </aside>
        </div>
      {:else}
        <div class="page-layout">
          <section class="locker-page">
            <div class="page-heading"><div><p class="eyebrow">PERSONALIZE SEU VISUAL</p><h1>Locker</h1></div><button class="button button-purple" type="button">♧ Loja</button></div>
            <div class="locker-toolbar">
              <div class="locker-tabs">
                <button class="locker-tab selected" type="button">Skins</button>
                <button class="locker-tab" type="button">Capas</button>
                <button class="locker-tab" type="button">Chapéus</button>
                <button class="locker-tab" type="button">Asas</button>
                <button class="locker-tab" type="button">Pets</button>
                <button class="locker-tab" type="button">Looks</button>
              </div>
              <div class="locker-tools"><div class="search-box"><span>⌕</span><span>Buscar...</span></div><button class="icon-button" type="button" aria-label="Etiquetas">◇</button><button class="icon-button" type="button" aria-label="Filtros">≡</button></div>
            </div>
            <div class="outfit-grid">
              <button class="outfit-card add-outfit" type="button" aria-label="Adicionar visual"><span>＋</span><small>Novo visual</small></button>
              {#each outfits as outfit}
                <button class="outfit-card" class:selected={outfit.selected} type="button">
                  <span class="favorite-star">{outfit.selected ? "★" : "☆"}</span>
                  <span class={"pixel-character outfit-character " + outfit.style}><span></span></span>
                  <strong>{outfit.name}</strong>
                </button>
              {/each}
            </div>
          </section>
          <aside class="details-panel locker-details">
            <p class="eyebrow">SEU PERSONAGEM</p><h2>Vicsoni</h2>
            <div class="avatar-stage locker-avatar-stage"><div class="pixel-character large-character"><span></span></div><span class="avatar-shadow"></span></div>
            <button class="save-button" type="button">▣ Salvar em Looks</button>
            <button class="button button-applied" type="button">Aplicado</button>
          </aside>
        </div>
      {/if}
    </main>
  </div>
</div>
