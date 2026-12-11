Translating the interface
=========================

Interface text lives in typed message catalogs under
``ui/src/lib/i18n/``; the design is in
:doc:`ADR-0020 </architecture/decisions/0020-interface-translations>`.
English (``messages/en.ts``) is the source and defines every key.

Using messages in components
----------------------------

Plain text uses ``t()``:

.. code-block:: html

   <script lang="ts">
     // a path relative to the component, e.g. from src/lib/settings/
     import { t, T } from "../i18n";
   </script>

   <h2>{t("settings.series.title")}</h2>
   <p>{t("settings.taste.learned", { picks: 12, rejects: 8, percent: 91 })}</p>

A message with inline tags uses the ``T`` component:

.. code-block:: html

   <!-- "In the loupe, <kbd>R</kbd> switches to the other file." -->
   <T key="settings.pairsHint" />
   <T key="settings.inFolder" params={{ folder: path }} />

Keys
----

Name keys ``area.thing``, for example ``settings.series.title``. Add the
English text to ``messages/en.ts``; the ``MessageKey`` type then makes
``t()`` reject unknown keys at compile time.

Placeholders
------------

Write ``{name}`` in the message and pass ``{ name: value }``. Numbers are
formatted for the current language.

Plurals
-------

A message that depends on a count is an object keyed by plural category,
selected by the ``count`` parameter:

.. code-block:: ts

   "settings.taste.picks": { one: "{count} pick", other: "{count} picks" },

A language provides the categories it needs (``one``, ``few``, ``many``,
``other``).

Inline tags
-----------

Messages may contain ``<strong>``, ``<em>``, ``<code>`` and ``<kbd>`` and
nothing else; render them with ``<T>``. HTML is not parsed.

What not to translate
---------------------

- File names and paths.
- Product names.
- Messages from the Rust backend (errors, explanations, preset labels,
  template previews); they stay English for now.

Where a sentence surrounds an input, it is split into a message before and
one after the input; keep that split in translations.

Adding a language
-----------------

#. Create ``ui/src/lib/i18n/messages/<code>.ts`` exporting a ``Catalog``.
#. Register it in ``LANGUAGES`` in ``languages.ts`` with the language's own
   name, for example ``"Українська"``.
#. Translate any subset of the keys; missing keys fall back to English.
#. Run ``npm run check -w ui`` and ``npm test -w ui``.
#. Open a pull request.

The project does not accept a Russian translation.
