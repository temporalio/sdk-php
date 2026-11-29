<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\FeatureParity\Analysis;

use Temporal\FeatureParity\Language\Language;
use Temporal\FeatureParity\Source\Sdk;
use Temporal\FeatureParity\Source\TokenIndex;
use Temporal\FeatureParity\Spec\EnumValue;
use Temporal\FeatureParity\Spec\Field;
use Temporal\FeatureParity\Spec\Rpc;

final class Matcher
{
    public function column(array $items, Sdk $sdk, TokenIndex $index): array
    {
        $column = [];
        foreach ($items as $item) {
            $status = match (true) {
                $item instanceof Rpc => $this->rpc($item, $sdk->language, $index),
                $item instanceof Field => $this->field($item, $sdk->language, $index),
                $item instanceof EnumValue => $this->enumValue($item, $sdk->language, $index),
            };
            if ($status !== Status::Covered && $sdk->usesEngine && $item->workerOnly) {
                $status = Status::Engine;
            }
            $column[$item->id] = $status;
        }

        return $column;
    }

    private function rpc(Rpc $rpc, Language $language, TokenIndex $index): Status
    {
        return $index->chunksOf([$language->methodToken($rpc)]) === [] ? Status::Missing : Status::Covered;
    }

    private function field(Field $field, Language $language, TokenIndex $index): Status
    {
        $accessorChunks = $index->chunksOf($language->accessorTokens($field));
        if ($accessorChunks === []) {
            return Status::Missing;
        }
        if (\array_intersect_key($accessorChunks, $index->chunksOf($language->typeTokens($field->owner))) === []) {
            return Status::Weak;
        }

        return Status::Covered;
    }

    private function enumValue(EnumValue $value, Language $language, TokenIndex $index): Status
    {
        if ($index->chunksOf([$value->value]) !== []) {
            return Status::Covered;
        }
        $shortChunks = $index->chunksOf($value->shortForms);
        if (\array_intersect_key($shortChunks, $index->chunksOf($language->typeTokens($value->owner))) !== []) {
            return Status::Covered;
        }

        return Status::Missing;
    }
}
