<?php

declare(strict_types=1);

namespace Shop;

use Acme\Builder\ActivityBuilder;
use Acme\Builder\Temporal;
use Temporal\Activity\ActivityCancellationType;

final class Steps
{
    public static function plain(): ActivityBuilder
    {
        return Temporal::newActivity()->withStartToCloseTimeout(5);
    }

    public static function abandoning(): ActivityBuilder
    {
        return Temporal::newActivity()->withCancellationType(ActivityCancellationType::ABANDON);
    }
}
