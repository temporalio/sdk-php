<?php

declare(strict_types=1);

namespace App\Claims;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChunkWorkflow
{
    #[WorkflowMethod]
    public function run(bool $chunks)
    {
        $shop = Shop::activities();
        $order = yield $shop->order();
        if ($chunks) {
            \array_chunk($order, 2);
        }
        yield $shop->ship();
    }
}
