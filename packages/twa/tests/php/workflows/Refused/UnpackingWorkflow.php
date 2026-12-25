<?php

declare(strict_types=1);

namespace App\Refused;

use App\Activities;
use Temporal\Activity\ActivityOptions;
use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnpackingWorkflow
{
    private ActivityProxy|Activities $activities;
    private int $moved = 0;

    public function __construct()
    {
        $this->activities = Workflow::newActivityStub(Activities::class, ActivityOptions::new()->withStartToCloseTimeout(5));
    }

    #[WorkflowMethod('Unpacking')]
    public function transfer(string $from, string $to, int $amount): \Generator
    {
        $withdrawal = array_values([$from, 'ref', $amount]);
        yield $this->activities->withdraw(...$withdrawal);
        yield $this->activities->deposit($to, 'ref', $amount);
        $this->moved = $amount;

        return $this->moved;
    }
}
