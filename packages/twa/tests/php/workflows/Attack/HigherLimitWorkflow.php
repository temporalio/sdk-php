<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class HigherLimitWorkflow
{
    private const LIMIT = 200;

    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $price = yield $shop->price();
        if ($price > self::LIMIT) {
            yield $shop->refund();
        } else {
            yield $shop->ship();
        }
    }
}
