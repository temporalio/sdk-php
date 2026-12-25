<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ClockSources
{
    #[WorkflowMethod]
    public function run()
    {
        \IntlCalendar::getNow();
        new \Carbon\Carbon();
        \Carbon\CarbonImmutable::parse('tomorrow');
        strtotime('today', null);
        intlcal_get_now();
        \Illuminate\Support\Carbon::today();
        date_create('2020-01-01 00:00:00 UTC');
        new \Carbon\Carbon('2020-01-01 00:00:00 UTC');
        \Carbon\CarbonImmutable::parse('2020-01-01 00:00:00 UTC');
        \Carbon\Carbon::createFromTimestamp(0);
    }
}
