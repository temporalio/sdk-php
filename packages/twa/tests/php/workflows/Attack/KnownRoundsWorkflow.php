<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class KnownRoundsWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $code = yield $shop->order();
        $count = 0;
        do {
            $count = $count + 1;
            if ($count === 3) {
                yield $shop->ship();
            }
        } while ($count < 2 || $code !== null && $count < 3);
    }
}
