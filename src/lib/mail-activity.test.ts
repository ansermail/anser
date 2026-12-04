import { expect, it } from "vitest";
import { makeDemo } from "./demo";
import { demoMailActivity } from "./mail-activity";

it("does not credit all mail from a shared From address to one sender", () => {
  const original = makeDemo().messages[0];
  const now = new Date(2026, 4, 5, 12);
  const received = [
    "First <updates@example.test>",
    "Second <updates@example.test>",
    "second <UPDATES@example.test>",
    "Third <updates@example.test>",
    "third <updates@example.test>",
    "updates@example.test",
  ].map((sender, index) => ({
    ...original,
    id: `received-${index}`,
    date: now.toISOString(),
    sender,
  }));
  const sent = [
    "First <updates@example.test>, Duplicate <UPDATES@example.test>",
    "Second <updates@example.test>",
  ].map((recipients, index) => ({
    ...original,
    id: `sent-${index}`,
    date: now.toISOString(),
    recipients,
    sourceFolder: "Sent",
  }));
  const activity = demoMailActivity([...received, ...sent], 2026, "", now);
  expect(activity.topReceived.map(({ name, count }) => [name, count])).toEqual([
    ["Second", 2],
    ["Third", 2],
    ["", 1],
  ]);
  expect(activity.topSent).toEqual([
    { email: "updates@example.test", name: "", count: 2 },
  ]);
});
