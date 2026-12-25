<?php

declare(strict_types=1);

namespace App\Lint;

use App\Activities;
use App\ChildWorkflow;
use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DroppedPromiseWorkflow
{
    private $activities;
    private bool $isReady = false;

    public function __construct()
    {
        $this->activities = Workflow::newActivityStub(Activities::class, ActivityOptions::new()->withStartToCloseTimeout(1));
    }

    #[WorkflowMethod]
    public function run()
    {
        $child = Workflow::newChildWorkflowStub(ChildWorkflow::class);
        $this->activities->bookHotel('Ann');
        $child->run('Ann');
        Workflow::await(fn() => $this->isReady);
        Workflow::awaitWithTimeout(5, fn() => $this->isReady);
        Workflow::timer(5);
        Workflow::executeActivity('bookHotel', ['Ann']);
        Workflow::executeChildWorkflow('Child');
        $hotel = $this->activities->bookHotel('Bob');
        $cars[] = $this->activities->reserveCar('Bob');
        $flights = ['Bob' => $this->activities->bookFlight('Bob')];

        yield Workflow::async(function () {
            $this->activities->bookHotel('Kim');
        });

        return \similar_text('Ann', $child::class, $percent);
    }
}
