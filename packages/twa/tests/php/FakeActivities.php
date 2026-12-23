<?php

declare(strict_types=1);

use App\Activities;
use App\SubscriptionActivities;
use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;
use Temporal\Exception\Failure\ApplicationFailure;

#[ActivityInterface]
final class FakeActivities implements Activities
{
    public function composeGreeting(string $greeting, string $name): string
    {
        return "{$greeting}, {$name}!";
    }

    public function withdraw(string $account, string $reference, int $amount): void {}

    public function deposit(string $account, string $reference, int $amount): void {}

    public function reserveCar(string $name): string
    {
        return 'car-1';
    }

    public function bookHotel(string $name): string
    {
        return 'hotel-1';
    }

    public function bookFlight(string $name): string
    {
        throw new ApplicationFailure('No seats', 'Full', true);
    }

    public function cancelCar(string $reservation, string $name): void {}

    public function cancelHotel(string $reservation, string $name): void {}

    public function cancelFlight(string $reservation, string $name): void {}

    #[ActivityMethod('price')]
    public function price(int $item): int
    {
        return $item + 3;
    }

    #[ActivityMethod('find_bad_nodes')]
    public function findBadNodes(array $nodes): array
    {
        return ['n1'];
    }

    #[ActivityMethod('assign_nodes')]
    public function assignNodes(array $nodes, string $job): void {}
}

final class FakeSubscriptionActivities implements SubscriptionActivities
{
    public function sendWelcomeEmail(string $userId): void {}

    public function sendEndOfTrialEmail(string $userId): void {}

    public function chargeMonthlyFee(string $userId): void {}

    public function sendMonthlyChargeEmail(string $userId): void {}

    public function processSubscriptionCancellation(string $userId): void {}

    public function sendSorryToSeeYouGoEmail(string $userId): void {}
}
