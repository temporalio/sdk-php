<?php

declare(strict_types=1);

namespace App\Rules;

use App\TripBookingWorkflow;
use Temporal\Twa\Activity;
use Temporal\Twa\Run;
use Temporal\Twa\World;

final class TripBookingRulesTest
{
    private static function world(): World
    {
        return World::of(TripBookingWorkflow::class)
            ->withArguments('anna', 'Anna')
            ->withFailures('bookFlight', 'full')
            ->withFailures('cancelCar', 'busy');
    }

    public function testFailedTripCancelsTheHotel(): void
    {
        self::world()->assertWhen(Run::status('failed'), Activity::of('bookHotel')->completed()->implies(Activity::of('cancelHotel')->started()));
    }

    public function testHotelIsCancelledOnlyAfterTheBooking(): void
    {
        self::world()->assertPrecedes(Activity::of('bookHotel')->completed(), Activity::of('cancelHotel')->started());
    }

    public function testFailedFlightLeadsToTheCancelOfTheCar(): void
    {
        self::world()->assertLeadsTo(Activity::of('bookFlight')->failed(), Activity::of('cancelCar')->started());
    }
}
