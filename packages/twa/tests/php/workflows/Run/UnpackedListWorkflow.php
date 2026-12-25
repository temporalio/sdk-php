<?php

declare(strict_types=1);

namespace App\Run;

use App\Activities;
use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnpackedListWorkflow
{
    #[WorkflowMethod('UnpackedList')]
    public function transfer(string $from, string $to, int $amount): \Generator
    {
        $activities = Workflow::newActivityStub(Activities::class, ActivityOptions::new()->withStartToCloseTimeout(5));
        $withdrawal = [$from, 'ref', $amount];
        yield $activities->withdraw(...$withdrawal);
        yield $activities->deposit(...[$to, 'ref', $amount]);

        return $amount;
    }
}
