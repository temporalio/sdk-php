<?php

declare(strict_types=1);

namespace App;

use Temporal\Activity\ActivityOptions;
use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Workflow;
use Temporal\Workflow\ActivityStubInterface;

final class ActivityStubs
{
    public static function activities(): ActivityProxy|Activities
    {
        return Workflow::newActivityStub(
            Activities::class,
            ActivityOptions::new()->withStartToCloseTimeout(2),
        );
    }

    public static function timedActivities(): ActivityProxy|Activities
    {
        Workflow::timer(10);

        return Workflow::newActivityStub(
            Activities::class,
            ActivityOptions::new()->withStartToCloseTimeout(2),
        );
    }

    public static function untypedTimedActivities(): ActivityStubInterface
    {
        Workflow::timer(10);

        return Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(2));
    }
}
