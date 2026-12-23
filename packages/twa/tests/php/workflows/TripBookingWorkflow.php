<?php

declare(strict_types=1);

namespace App;

use Temporal\Activity\ActivityOptions;
use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TripBookingWorkflow
{
    private ActivityProxy|Activities $activities;

    public function __construct()
    {
        $this->activities = Workflow::newActivityStub(
            Activities::class,
            ActivityOptions::new()->withStartToCloseTimeout('1 hour'),
        );
    }

    #[WorkflowMethod('TripBooking')]
    public function bookTrip(string $name): \Generator
    {
        $saga = new Workflow\Saga();
        $saga->setParallelCompensation(true);

        try {
            $car = yield $this->activities->reserveCar($name);
            $saga->addCompensation(fn() => yield $this->activities->cancelCar($car, $name));

            $hotel = yield $this->activities->bookHotel($name);
            $saga->addCompensation(fn() => yield $this->activities->cancelHotel($hotel, $name));

            $flight = yield $this->activities->bookFlight($name);
            $saga->addCompensation(fn() => yield $this->activities->cancelFlight($flight, $name));

            return ['car' => $car, 'hotel' => $hotel, 'flight' => $flight];
        } catch (\Throwable $e) {
            yield $saga->compensate();
            throw $e;
        }
    }
}
