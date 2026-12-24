<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MappedRowsWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $names = array_map(fn(array $row): string => $row['paid'] ? 'high' : 'low', yield $shop->rows());
        if ($names[0] === 'high') {
            yield $shop->refund();
        } else {
            yield $shop->ship();
        }
    }
}
