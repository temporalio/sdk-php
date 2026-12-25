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
    public function revision(string $from, string $to, int $amount): \Generator
    {
        $activities = Workflow::newActivityStub(Activities::class, ActivityOptions::new()->withStartToCloseTimeout(5));
        $validation = [$from, 'ref', $amount];
        yield $activities->validate(...$validation);
        yield $activities->release(...[$to, 'ref', $amount]);

        return $amount;
    }
}
