<!-- A message with inline tags (`format.ts` INLINE_TAGS), rendered as
     elements without parsing HTML. Plain messages use `t()` directly. -->
<script lang="ts" generics="K extends MessageKey">
  import { i18n } from "./i18n.svelte";
  import type { ArgsOf, MessageKey } from "./languages";

  let { key, params }: { key: K; params?: ArgsOf<K>[0] } = $props();
  const parts = $derived(
    i18n.parts(key, ...((params === undefined ? [] : [params]) as ArgsOf<K>)),
  );
</script>

{#each parts as part, i (i)}{#if part.tag === "strong"}<strong
      >{part.text}</strong
    >{:else if part.tag === "em"}<em>{part.text}</em
    >{:else if part.tag === "code"}<code>{part.text}</code
    >{:else if part.tag === "kbd"}<kbd>{part.text}</kbd
    >{:else}{part.text}{/if}{/each}
