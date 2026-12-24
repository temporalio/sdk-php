<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Activity\ActivityOptions;
use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Workflow;

final class Shop
{
    public static function activities(): ActivityProxy|ShopActivity
    {
        return Workflow::newActivityStub(ShopActivity::class, ActivityOptions::new()->withStartToCloseTimeout(5));
    }
}
