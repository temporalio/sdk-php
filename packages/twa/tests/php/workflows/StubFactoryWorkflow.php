<?php

declare(strict_types=1);

namespace App;

use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StubFactoryWorkflow
{
    private ActivityProxy|Activities $activities;

    public function __construct()
    {
        $this->activities = ActivityStubs::activities();
    }

    #[WorkflowMethod('StubFactory')]
    public function book(string $name): \Generator
    {
        $saga = new Workflow\Saga();

        try {
            $car = yield $this->activities->reserveCar($name);
            $saga->addCompensation(fn() => $this->activities->cancelCar($car, $name));

            return yield $this->activities->bookHotel($name);
        } catch (\Throwable $e) {
            yield $saga->compensate();
            throw $e;
        }
    }
}
