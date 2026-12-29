# Tool choice

Can a model tell from the descriptions which tool to call?

`cases.json` holds 40 requests in a person's words. Each lists the tools that are
a right first call. Most were written around pairs that are easy to confuse, such
as `onto_justify` and `onto_provenance`, or `onto_module_extract` and
`onto_segment_retrieve`; `why` says what separates them.

`run_tool_choice.py` gives a model the server's real tool list and one request,
and scores the first tool it calls. No tool is run. The steps are at the top of
the script.

## Before you change a description

1. Export the tool list from `main` and run it. Keep the result.
2. Make the change, rebuild, export and run again with the same model.
3. Compare. A shorter description that sends a request to the wrong tool is a
   worse description.

One run is a small sample. Each request is asked three times by default, and
`--repeats` changes that. Read the list of cases that changed before the headline
accuracy. `compare` counts only the cases both runs scored, so a case that one run
skipped does not move its accuracy.

Every call sends the whole tool list, so a run reads several million tokens. The
script caches the list, which makes most of them cheaper.

## What it does not measure

It scores the first call only. Arguments, later calls and the quality of the
final answer are out of scope. The requests were drafted with the descriptions in
view, so real requests will be messier.

The cases cover 41 of the registered tools. A change to a description no case
accepts needs a case first.

No model results are checked in yet.
