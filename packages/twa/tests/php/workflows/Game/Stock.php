<?php

declare(strict_types=1);

namespace App\Game;

use Temporal\Activity\ActivityOptions;
use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Workflow;

final class Stock
{
    public static function activities(): ActivityProxy|StockActivity
    {
        return Workflow::newActivityStub(StockActivity::class, ActivityOptions::new()->withStartToCloseTimeout(5));
    }
}
