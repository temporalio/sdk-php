<?php

declare(strict_types=1);

namespace App\AfterCancel;

use App\Activities;
use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LateRejectionWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $activities = Workflow::newActivityStub(Activities::class, ActivityOptions::new()->withStartToCloseTimeout(1));
        $booking = Workflow::async(fn() => yield $activities->bookHotel('Ann'));
        yield Workflow::timer(2);
        try {
            $booking->cancel();
            yield $booking;
        } catch (CanceledFailure) {
            yield Workflow::asyncDetached(fn() => yield $activities->cancelHotel('1', 'Ann'));
        }

        return yield $activities->bookFlight('Ann');
    }
}
