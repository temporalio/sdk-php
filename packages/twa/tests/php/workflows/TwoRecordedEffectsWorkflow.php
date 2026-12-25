<?php

declare(strict_types=1);

namespace App;

use Temporal\Activity\ActivityOptions;
use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TwoRecordedEffectsWorkflow
{
    private ActivityProxy|Activities $activities;

    public function __construct()
    {
        $this->activities = Workflow::newActivityStub(
            Activities::class,
            ActivityOptions::new()->withStartToCloseTimeout(5),
        );
    }

    #[WorkflowMethod('MediaRevision')]
    public function revision(string $from, string $to, string $reference, int $amount): \Generator
    {
        $first = yield Workflow::sideEffect(fn() => 0);
        $second = yield Workflow::sideEffect(fn() => 0);
        if ($first !== 1 || $second !== 2) {
            yield Workflow::timer(1);
        }
        yield $this->activities->validate($from, $reference, $amount);
        yield $this->activities->release($to, $reference, $amount);
    }
}
