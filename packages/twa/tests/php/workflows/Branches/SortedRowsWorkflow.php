<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SortedRowsWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $rows = yield $shop->rows();
        usort($rows, fn(array $first, array $second): int => $first['price'] > $second['price'] ? 1 : -1);
        if ($rows[0]['paid']) {
            yield $shop->refund();
        } else {
            yield $shop->ship();
        }
    }
}
