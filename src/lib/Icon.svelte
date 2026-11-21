<script lang="ts">
  const icons = {
    home: "/icons/home.svg",
    instances: "/icons/instances.svg",
    instanceStack: "/icons/instance-stack.svg",
    locker: "/icons/locker.svg",
    settings: "/icons/settings.svg",
    language: "/icons/language.svg",
    discord: "/icons/discord.svg",
    updates: "/icons/updates.svg",
    memory: "/icons/memory.svg",
    window: "/icons/window.svg",
    resources: "/icons/resources.svg",
    info: "/icons/info.svg",
    minimize: "/icons/minimize.svg",
    maximize: "/icons/maximize.svg",
    close: "/icons/close.svg",
    play: "/icons/play.svg",
    versionSettings: "/icons/version-settings.svg",
    viewAll: "/icons/view-all.svg",
    serverPlay: "/icons/server-play.svg",
    recentPlay: "/icons/recent-play.svg",
    tags: "/icons/tags.svg",
    filters: "/icons/filters.svg",
    group: "/icons/group.svg",
    newInstance: "/icons/new-instance.svg",
    instancePlay: "/icons/instance-play.svg",
    enter: "/icons/enter.svg",
    launch: "/icons/launch.svg",
    shop: "/icons/shop.svg",
    skins: "/icons/skins.svg",
    capes: "/icons/capes.svg",
    hats: "/icons/hats.svg",
    wings: "/icons/wings.svg",
    pets: "/icons/pets.svg",
    looks: "/icons/looks.svg",
    addOutfit: "/icons/add-outfit.svg",
    favorite: "/icons/favorite.svg",
    favoriteOff: "/icons/favorite-off.svg",
    save: "/icons/save.svg",
    applied: "/icons/applied.svg",
    accountOffline: "/icons/account-offline.svg",
    microsoft: "/icons/microsoft.svg",
    addAccount: "/icons/add-account.svg",
    removeAccount: "/icons/remove-account.svg",
    reset: "/icons/reset.svg",
    notifications: "/icons/notifications.svg",
    edit: "/icons/edit.svg",
  } as const;

  export let name: keyof typeof icons;

  $: iconSource = icons[name];
</script>

<span
  class="ui-icon"
  style={`--icon-source: url("${iconSource}")`}
  aria-hidden="true"
></span>
