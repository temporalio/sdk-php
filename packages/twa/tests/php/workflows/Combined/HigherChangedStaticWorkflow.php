<?php

declare(strict_types=1);

namespace App\Combined;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class HigherChangedStaticWorkflow
{
    private static int $limit = 200;

    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $price = yield $shop->price();
        self::$limit++;
        if ($price > self::$limit) {
            yield $shop->refund();
        } else {
            yield $shop->ship();
        }
    }
}
