<?php

declare(strict_types=1);

namespace App\Compensations;

use App\Activities;
use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\Saga;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ParallelCompensationWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $activities = Workflow::newActivityStub(Activities::class, ActivityOptions::new()->withStartToCloseTimeout(1));
        $saga = new Saga();
        $saga->setParallelCompensation(true);
        $saga->addCompensation(fn() => yield $activities->cancelHotel('1', 'Ann'));
        $saga->addCompensation(fn() => yield $activities->cancelFlight('1', 'Ann'));
        try {
            yield $activities->reserveCar('Ann');
        } catch (\Throwable $error) {
            yield $saga->compensate();
            throw $error;
        }

        return 'done';
    }
}
