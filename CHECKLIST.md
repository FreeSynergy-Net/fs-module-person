# Checklist of fs-module-person

What is left to complete THIS repo (see the rules of the central checklist; an item that changes two or more repos stays there).

## Open

- [ ] The conformance suite of `fs-module` cannot send a revision with a sample call, so `person.update` and `person.delete` (`expect: required`) have no sample in `crates/fs-person-service/tests/conformance.rs` (rules 7 and L2-4 do not run on them here; `crud_expect.rs` covers the calls). Change belongs to fs-kernel-interfaces (`Sample` with an expected revision taken from the row); then add the two samples here.
- [ ] `me` (the anchor record, form `me`) serves no `revision`: it has no update command today. When the anchor gets a record command with `expect: required`, serve its revision too (rule 11c will then say so).
- [ ] The `Invocation.expect` field and `Param.carried` stay in the contract until 0.7.0; when 0.7.0 lands, drop what is deprecated and check `expect_slot.rs` for the final accessor.
- [ ] The form `tiles@1.1.0` is served from the projection of `rows` and so sends the value `nicknames`, which its entry in `catalog/forms.json` does not list (conformance rule 3 "value paths are declared fields" is red for it unless the fixture adds the field by hand, as `tests/conformance.rs` does today). Decide: list `nicknames` in `tiles` (change in fs-interfaces `schema/forms.txt` and the catalog) or send only the tile columns; then remove the line from the fixture.
- [ ] Change log: record a change per write (activity id, object, revision before and after, kind, program), list it in `changes`, return it as `Applied.change` and name its command in `command_of`; `revert` for `person.update`. Taking back the human-only `me.create` and `person.delete` needs its own security call before it is built. Only after that may `LEVEL` and `form_source_level` say 2 (today `changes` is empty and `revert` is refused 422 because nothing is recorded; the rows L2-2 to L2-11 and HR1 to HR6 of the `fs-module` suite then run on person).
- [ ] 0.7.0 (C2 + C3, with fs-kernel-interfaces and the forms host): `hello` lists the methods a source serves and the host decides per method, not per level. Person then says it serves `invokeIf` (compare-and-set), `introduce`, `watch` and `changes`, and not `revert`, without claiming level 2.
