<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MixedListWorkflow
{
    #[WorkflowMethod]
    public function run(string $form)
    {
        $shop = Shop::activities();
        $unknown = yield $shop->rows();
        $place = 0;
        $handles = [Workflow::getLogger(), $unknown];
        $rest = [1, 2, 3];
        unset($rest[2]);
        $list = ['unknown' => $unknown];
        $list['rest'] = $rest;
        $list['rest'][] = 7;
        $changed = [1, 2];
        $changed[$unknown] = 3;

        if ($form === 'logger' && $handles[$place] === null) {
            yield $shop->ship(1);
        }
        if ($form === 'next key' && isset($list['rest'][3])) {
            yield $shop->ship(1);
        }
        if ($form === 'unknown key' && $changed[0] === 1) {
            yield $shop->ship(1);
        }
        if ($form === 'whole array' && [1, $unknown] === [1, 2]) {
            yield $shop->ship(1);
        }
    }
}
