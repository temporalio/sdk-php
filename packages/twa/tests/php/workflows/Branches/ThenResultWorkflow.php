<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ThenResultWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $level = $shop->price()->then(fn(float $price): string => $price > 99.5 ? 'high' : 'low');
        yield $shop->label();
        if ((yield $level) === 'high') {
            yield $shop->ship();
        }
    }
}
