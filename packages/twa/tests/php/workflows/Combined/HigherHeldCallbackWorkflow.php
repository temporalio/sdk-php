<?php

declare(strict_types=1);

namespace App\Combined;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class HigherHeldCallbackWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $price = yield $shop->price();
        $isHigh = static function (float $item) {
            $limit = 200;

            return $item > $limit;
        };
        if (array_filter([$price], $isHigh) !== []) {
            yield $shop->refund();
        } else {
            yield $shop->ship();
        }
    }
}
