<!-- A message with inline tags (`format.ts` INLINE_TAGS), rendered as
     elements without parsing HTML. Plain messages use `t()` directly. -->
<script lang="ts">
  import { segments, type Params } from "./format";
  import { t } from "./i18n.svelte";
  import type { MessageKey } from "./languages";

  let { key, params }: { key: MessageKey; params?: Params } = $props();
  const parts = $derived(segments(t(key, params)));
</script>

{#each parts as part, i (i)}{#if part.tag === "strong"}<strong
      >{part.text}</strong
    >{:else if part.tag === "em"}<em>{part.text}</em
    >{:else if part.tag === "code"}<code>{part.text}</code
    >{:else if part.tag === "kbd"}<kbd>{part.text}</kbd
    >{:else}{part.text}{/if}{/each}
