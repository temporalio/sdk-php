<?php

declare(strict_types=1);

namespace App;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;

#[ActivityInterface]
interface Activities
{
    #[ActivityMethod('composeGreeting')]
    public function composeGreeting(string $greeting, string $name): string;

    #[ActivityMethod('withdraw')]
    public function withdraw(string $account, string $reference, int $amount): void;

    #[ActivityMethod('deposit')]
    public function deposit(string $account, string $reference, int $amount): void;

    #[ActivityMethod('reserveCar')]
    public function reserveCar(string $name): string;

    #[ActivityMethod('bookHotel')]
    public function bookHotel(string $name): string;

    #[ActivityMethod('bookFlight')]
    public function bookFlight(string $name): string;

    #[ActivityMethod('cancelCar')]
    public function cancelCar(string $reservation, string $name): void;

    #[ActivityMethod('cancelHotel')]
    public function cancelHotel(string $reservation, string $name): void;

    #[ActivityMethod('cancelFlight')]
    public function cancelFlight(string $reservation, string $name): void;
}
