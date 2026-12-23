<?php

declare(strict_types=1);

namespace App\Rules;

use App\TripBookingWorkflow;
use Temporal\Twa\Run;
use Temporal\Twa\World;

final class TripBookingViolationsTest
{
    private static function world(): World
    {
        return World::of(TripBookingWorkflow::class)
            ->withArguments('anna', 'Anna')
            ->withFailures('bookFlight', 'full')
            ->withFailures('cancelCar', 'busy');
    }

    public function testFailedTripCompensatesTheHotel(): void
    {
        self::world()->assertCompensated('bookHotel', 'cancelHotel');
    }

    public function testFailedCompensationHidesTheOriginalFailure(): void
    {
        self::world()->assertWhen(Run::status('failed'), Run::result('previous', 'message')->equals('full'));
    }
}
