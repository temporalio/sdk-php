<?php

declare(strict_types=1);

namespace App\Refused;

use App\Activities;
use Temporal\Activity\ActivityOptions;
use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

use function Symfony\Component\String\u;

#[WorkflowInterface]
final class VendorFunctionWorkflow
{
    private ActivityProxy|Activities $activities;

    public function __construct()
    {
        $this->activities = Workflow::newActivityStub(Activities::class, ActivityOptions::new()->withStartToCloseTimeout(5));
    }

    #[WorkflowMethod('VendorFunction')]
    public function book(string $name): \Generator
    {
        $car = yield $this->activities->reserveCar(u($name)->upper()->toString());
        try {
            return yield $this->activities->bookHotel($name);
        } catch (\Throwable $error) {
            yield $this->activities->cancelCar($car, $name);
            throw $error;
        }
    }
}
