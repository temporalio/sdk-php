<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RestartedNumberWorkflow
{
    private int $labels = 0;
    private int $credits = 0;
    private array $parcels = [];
    private bool $isClosed = false;

    #[WorkflowMethod('RestartedNumber')]
    public function run(string $depot, int $day = 0)
    {
        while (!$this->isClosed) {
            if ($this->parcels !== []) {
                yield from $this->ship();
                continue;
            }
            $day++;
            yield Workflow::executeActivity('openDay', ["$depot-$day"]);
            yield Workflow::executeActivity('showCredits', [$this->credits]);
            $this->labels = 0;
            if (Workflow::getInfo()->shouldContinueAsNew) {
                return yield Workflow::continueAsNew('RestartedNumber', [$depot]);
            }
            yield Workflow::timer(86400);
        }
    }

    #[SignalMethod]
    public function order(string $parcel): void
    {
        $this->parcels[] = $parcel;
        if ($parcel !== '') {
            $this->credits += 1;
        }
    }

    private function ship(): \Generator
    {
        $parcel = \array_shift($this->parcels);
        $number = $this->nextLabel();
        yield from $this->send("label-$number", $parcel);
        if (Workflow::getInfo()->shouldContinueAsNew) {
            yield Workflow::newContinueAsNewStub(self::class)->run($parcel, $this->credits);
        }
    }

    private function nextLabel(): int
    {
        $this->labels = $this->labels + 1;

        return $this->labels;
    }

    private function send(string $label, string $parcel): \Generator
    {
        yield Workflow::executeActivity('send', [$label, $parcel]);
    }
}
