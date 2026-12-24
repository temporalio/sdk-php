<?php

declare(strict_types=1);

namespace App\Lint;

use App\Activities;
use Temporal\Activity\ActivityOptions;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UsedPromiseWorkflow
{
    private $activities;
    private $next;

    public function __construct()
    {
        $this->activities = Workflow::newActivityStub(Activities::class, ActivityOptions::new()->withStartToCloseTimeout(1));
        $this->next = Workflow::newContinueAsNewStub(self::class);
    }

    #[WorkflowMethod]
    public function run(array $names)
    {
        yield $this->activities->bookHotel('Ann');
        $hotel = $this->activities->bookHotel('Bob');
        $cars[] = $this->activities->reserveCar('Bob');
        $flight = $this->activities->bookFlight('Bob');
        $timer = Workflow::timer(5);
        $this->activities->bookHotel('Kim')->then(fn() => null);
        Workflow::async(fn() => yield $flight);
        Workflow::asyncDetached(function () use ($timer) {
            yield $timer;
        });
        yield Promise::all([...$cars, ...\compact('hotel')]);
        Workflow::continueAsNew('Used');
        $this->next->run($names);
    }
}
