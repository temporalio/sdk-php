<?php

declare(strict_types=1);

namespace Example\Inputs;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Hostel
{
    private int $booked = 0;
    private int $refused = 0;
    private bool $late = false;

    /**
     * @param list<string> $rooms
     */
    #[WorkflowMethod]
    public function run(array $rooms)
    {
        Workflow::async(function () {
            yield Workflow::timer(3600);
            $this->late = true;
        });
        foreach ($rooms as $room) {
            Workflow::async(function () use ($room) {
                try {
                    yield Workflow::executeActivity('book', [$room], ActivityOptions::new()->withScheduleToCloseTimeout(60), 'void');
                    $this->booked++;
                } catch (ActivityFailure) {
                    $this->refused++;
                }
            });
        }
        yield Workflow::await(fn() => $this->refused > 0 || $this->booked === \count($rooms));
    }
}
